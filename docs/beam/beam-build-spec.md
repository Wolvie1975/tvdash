# Beam dashboard for tvdash v1: build spec

Written 2026-12-25 against `development` at `fd13999` (v1.26.0). Branch: `feature/beam-ui`.

Beam is a sixth dashboard for v1, on the TV only. A round **lens** at the bottom of the screen is the light source. Its light points at, projects or fans out whatever you're on.

- **Pictures:** [`screens/`](screens/), 1920 × 1080. They show samples: artwork, scores, dates and Leaf numbers aren't real.
- **Moving opening:** open [`opening-preview.html`](opening-preview.html) in a browser.
- **How to add a dashboard:** [`docs/new-dashboard.md`](../new-dashboard.md). Follow it; this spec only says what's different.
- Beam was first drawn for the Android app. That version (`docs/android/` on `feature/android`) is **not** this one.

> **Rules**
> - Follow `GEMINI.md`. Jason authorized local Beam builds and tests on 2026-12-26. Use the memory limits and single job in section 9.
> - You can't see the TV. Never report something visual as working. List what to check.
> - Shared code must not name Beam. If Beam needs something new, add a field or method to `Info` or `Dashboard`.
> - No new crates. Don't change other dashboards.
> - If a name here doesn't match the code, use the real one. If the intent can't be met, stop and say so.

---

## 1. What's shared and what's new

| Part | Beam |
|---|---|
| Player controls, ticker, screensavers, weather warnings, dashboard picker, sleep | Shared, unchanged |
| Settings | **The shared big-button page**, in Beam's colors (section 6.11) |
| Data | The globals the other dashboards use. Gaps are in section 8 |
| Focus | `nav::page::PageFocus`, starting from `src/metro/` |
| Lens, rays, fans, tray, screen, opening | New |

Beam has no Search page, like Cinematic.

### `Info`

```rust
static INFO: Info = Info {
    ui: DashboardUi::Beam,
    built_in: cfg!(feature = "ui-beam"),
    // Left to right around the lens.
    tabs: &[Tab::Apps, Tab::Collections, Tab::Library, Tab::Home, Tab::Information, Tab::Sports, Tab::Settings],
    settings_area: Rect { x: 96.0, y: 140.0, w: 1728.0, h: 700.0 },
    search: false,
    page_while_playing: true,
    movie_tab: "cast",
    about_show: false,
    all_sports_days: true,
    library: LibraryInfo { shelf: 60, rail: true, all_episodes: false, episode_counts: true, browse: true },
};
```

`menu_below()` is true. The `LibraryInfo` values are Float's; change them if the pages need something else.

Id `beam`, name "Beam", feature `ui-beam`, last in the picker. The font is **Outfit**, already added as `assets/fonts/Outfit.ttf` with its license.

---

## 2. Test this first

Three things could be rough or slow on the TV laptop. Build them as a plain Home page before anything else (commit 2), and let Jason look.

| Risk | How to build it | If that doesn't work |
|---|---|---|
| **Artwork in a wedge.** Slint can't clip a picture to a `Path` | Draw the artwork as a normal rectangle. Cover both sides with a `Path` in the background color, then draw the side rays on top | Cut the shape into the picture's alpha in Rust, once per picture |
| **Glow.** Radial gradients up to 1,120 px wide | `@radial-gradient(circle, …)` in a square element. Check where 100 % falls; the numbers here are true radii | A small PNG, tinted |
| **Moving light** | Move and turn things with properties at the display's rate. Never rebuild `Path` commands on each frame if a rotation or scale will do | Shorter moves, or fades |

---

## 3. Drawing

Everything is in 1920 × 1080 design px, scaled by `TvUi.u`. Text is never smaller than 22 px.

### 3.1 Colors and type

| Token | Value |
|---|---|
| Background | `#07080C` |
| Text / soft / softer | `#FFFFFF` / `#E8EBF0` / `#D5D9E2` |
| Surface / focused surface | `#171A22` / `#262A35` |
| Leaf, on, good | `#7EE0B0` |
| Live | `#FF9D94` |
| Advisory | `#FFD27A` with `#1F1605` text |
| Quit | `#FF8A80` |

| Section | Color | Text on it |
|---|---|---|
| Apps | `#FF9D8A` | `#1B0D0A` |
| Collections | `#B79BFF` | `#150D26` |
| Library, Movie, Show | `#8AB4FF` | `#0A1222` |
| Home | `#FFE2A0` | `#1B1405` |
| Information | `#8FE3C0` | `#0C2219` |
| Sports | `#FFD27A` | `#1F1605` |
| Settings | `#C8CED8` | `#12161D` |

Outfit weights: 200 for the clock and very large numbers, 400 text, 500 labels, 600 titles. The colors are fixed: the app theme doesn't change Beam, so leave the Theme row out of Beam's Display settings.

### 3.2 Geometry

Two centers. Angles are from straight up, left is negative.

```text
C (rays)            = (960, 1150)
L (lens, fans, tray) = (960, 1080)
x = cx + r · sin(a)      y = cy − r · cos(a)
```

`ring_geom::wedge_path`, `clock_polar` and `wedge_hit` already use clock angles. Reuse them, and move them somewhere neutral if Orbit owns anything you need.

### 3.3 The lens

| | Home | Other pages |
|---|---|---|
| Black disc | r 286 | r 215 |
| Inner disc | r 262, `#2A2720` center to `#0D0E13` edge | r 118, `#121318` |
| Leaf ring | r 274, 16 wide | r 202, 10 wide |
| Section wedges | none, the sections are rays | r 126 to 166, 38 % opaque; the current one to r 184, opaque |
| Clock | 108 px, weight 200 | 58 px, weight 300 |
| Under it | Date and weather, then the Leaf line, 24 px | Temperature, 24 px |
| Glow | r 560, section color 50 % at 0.48 to 0 | r 560, section color 50 % at 0.3 to 0 |

- **Wedges:** each is 180° ÷ the number of sections, with a 0.9° gap on both sides. Beam always shows all seven sections, including Sports, even when the shared Sports setting is off. Leave that setting unchanged for other dashboards.
- **Page name:** x 1192, y 1006, 36 px, weight 500, in the section color. A focused wedge shows its own name there. Movie, Show, Browse all's fan, Collections, Scoreboard and Competitions leave the page name out, because something else is there. While a wedge is focused, show its name above the lens instead.
- **Leaf ring:** a half circle for 0 to 100 %, from the left. The filled part is `#7EE0B0`, the track white at 16 %, with a short white tick at the target on Home. Shown while `leaf-state` is `charging` or `done`. Otherwise leave out the ring and the Leaf line.
- The lens isn't drawn during video.

### 3.4 Focus

- Buttons, cards and rows: 5 px of background color, then 4 px white. Posters: 6 and 5.
- **Only one white outline on screen.** Something selected but not focused gets the same outline in the section color.
- Hover does the same as focus everywhere, for the air mouse.

---

## 4. Moving around

| Key | Does |
|---|---|
| Arrows | As described per page |
| OK | Opens, plays or changes |
| Back | One level up. On Home, return to Resume or Play if available. On another section’s first page, focus the lens. On the lens, go Home |
| ▼ from the last thing on a page | The lens |
| On the lens | ◀ ▶ picks a section, OK opens it, ▲ returns to the page |
| Wheel | Up and down through lists, and turns the tray and the year selector |
| A letter key | Jumps in Browse all and Collections |

**Nothing scrolls sideways, on any page.** Lists scroll up and down. ◀ ▶ only moves the highlight between things already on screen, and stops at the ends.

**Fans** (letters, seasons, leagues, event types) all work the same: ◀ ▶ turns to the next one and the list above follows after 250 ms, ▲ or OK goes up into the list, ▼ goes to the lens. Clicking one picks it.

---

## 5. Shared pieces

| Piece | Used on | Details |
|---|---|---|
| **Fan** | Browse all, Movie, Show, Scoreboard, Competitions | Half disc around L: r 461 on Browse all, 440 elsewhere. The light: a wedge from the lens to the rim, about ±4° at the rim, in the section color at 55 to 75 %. Items at r 338 to 348, letters at r 425 |
| **Screen** | Library, Collections | Rounded picture, r 20 to 22, with a dark gradient over its lower part. A triangle of light at 20 to 24 % joins it to the lens |
| **Spotlight** | Apps, Information | A circle with a white 5 px outline, joined to the lens by a cone: 42 % at the lens, 18 to 20 % at the circle |
| **Tray** | Collections, opening | Slots between r 240 and 344 around L |
| **Upright beam** | One collection | `(905,1080) (842,0) (1078,0) (1015,1080)`, 60 % at the lens to 12 % at the top |

**Movement:** the light sweeps to its new place in 250 ms, ease-out. When the section changes, the glow and wedges change color over 300 ms. From Home to another page the lens shrinks in 300 ms, and grows again on the way back. When a movie is opened from Library, the picture on the screen grows to fill the TV in 350 ms.

---

## 6. Pages

### 6.1 Home

<img src="screens/01-home.png" width="720">

- **Middle ray:** `(960,1150) (18,−150) (1902,−150)`, about ±36°, filled with the What's On artwork.
- **Side rays:** centered on ±44°, ±58.6° and ±73°, in the section color at 13 %. Left from the top: Library, Collections, Apps. Right: Information, Sports, Settings. Labels at r 900, 880 and 800 from C.
- **Second lines:** the newest just added title, the number of collections, the last two apps, the next rain or snow (else today's high and low), "Scoreboard". Settings has none.
- **Title** 80 px, then show, episode, time left and end time. **Resume** or **Play**, and **Show page** or **Movie page** when `hero-page` says so.
- **Four circles** of 112 px at r 362 from L, at ±11° and ±33°: Continue watching. The first is what the page is about. Moving to another shows its artwork, title and times.
- **Arrows:** starts on Resume. ▼ goes to the circles. ◀ from Resume or the first circle goes to Library's ray, ▶ from the last button or circle to Information's. ▲ ▼ moves between the rays on one side. OK on a circle plays it.
- **Nothing to continue:** the newest just added title with Play, and no circles.
- **No playable title:** keep the clock, weather and all six side rays over a generic background. Omit the title, playback buttons and circles.
- No sports scores on Home.

### 6.2 Apps

<img src="screens/02-apps.png" width="720">

- Every visible site, **last used first**, six across. Columns at x 210, 510, 810, 1110, 1410 and 1710; rows at y 250 and 590. More than twelve: a third row, and the page scrolls.
- Logos at most 184 × 84, 72 % opaque. The selected one is 200 × 100, opaque, in the spotlight circle (r 150).
- Under each: when it was last used ("20 min ago", "Tuesday", "Dec 14"). Never used: nothing.
- YouTube Music's logo goes on a red circle. A site without a logo shows its name.
- OK opens it. The light passes behind the logos of the bottom row.

### 6.3 Information

<img src="screens/03-information.png" width="720">

- **Left:** the weather now (230 px), tonight every 2 hours, and the next five days.
- **Right:** the Leaf at (1440, 330), r 240, with a full-circle ring: charge, "85% by 12:10 AM". Not charging: grey ring and "Not charging". Done: "85% · done". Offline: the last value with its time.
- **Focus:** the Leaf and the advisory. The light points at the one with focus; for the advisory it's a cone to the yellow label. OK on the Leaf checks it again (`check-leaf`), OK on the advisory opens its details.
- No Leaf set up: leave it out, and the light rests on the weather.

### 6.4 Library

<img src="screens/04-library.png" width="720">

- **Screen** at (90, 60), 1180 × 664: the selected title's artwork, title, `2024 · 2 h 46 m · PG-13 · 1 h 12 m left · ends 9:54`, **Resume** or **Play**, and **Details**.
- **Movies / TV Series** switch on the screen. Movies is the default.
- **Posters** 148 × 222, three across, three rows in view, scrolling down. Every one shows its year; a bar shows progress.
- **Shelves** bottom left: Continue watching, Just added (TV: Start watching), New releases, Browse all with the count.
- **Arrows:** starts on Resume. ▶ goes to the posters, where the screen follows the highlight after 250 ms. OK on a poster opens its page. ◀ from the first column returns to Resume. ▼ from Resume goes to the shelves, ▲ to the switch.

### 6.5 Browse all

<img src="screens/05-browse-all.png" width="720">

- **Letters:** All, #, A to Z at r 425, from −81° to +81°, 6° apart. Letters without titles are grey and skipped (`letter-counts`).
- **Opens on All:** 10 random titles in A–Z order, new on every visit, as in the other dashboards.
- **Posters** 152 × 228, five across, two rows in view. The next row fades in behind the letters. Year under each, details of the selected one on the right, "1–10 of 84 movies" on the left.
- **▲ ▼** goes through the rows. After a letter's last title **the next letter's titles follow**, and the light moves to that letter. This doesn't apply to All: ▼ from its last row goes to the letters.
- **◀ from the first poster of a row goes to the letters**, so they can be reached from any row. ▲ from the first row goes to the Movies / TV Series switch. "‹ Library" and Back go to Library.
- Load the next letter before it's needed, about one row ahead, so scrolling doesn't stop.

### 6.6 Movie

<img src="screens/06-movie.png" width="720">

- The backdrop fills the TV, darkened on the left and at the bottom.
- Title 88 px, `short-meta`, summary (3 lines), **Resume** or **Play**, time left and end time.
- **Round buttons** of 88 px at r 338, at −64°, −32°, 0°, 32° and 64°: From start, Trailer, Cast & crew, Collection, Extras. Leave out what doesn't apply and center the rest.
- **Arrows:** starts on Resume. ▼ goes to the round buttons, ◀ ▶ moves along them.
- **Cast & crew** and **Extras** open a list over the darkened backdrop, scrolling down. Not drawn: keep it plain and show Jason.

### 6.7 Show

<img src="screens/07-show.png" width="720">

- **Left:** title, years, rating and genre, the next episode with time left and end time, **Resume** or **Play**, then Trailer, Cast & crew, Extras.
- **Episodes** 290 × 163, four across, two rows in view, scrolling down: number, title, length. ✓ = watched, a bar = part-watched. Opens with the next episode in view, outlined in blue.
- **Seasons** on the fan, 92 px circles at r 338, ✓ when finished. Specials: "Sp". From nine seasons on, smaller circles; from 17 on, plain numbers like the letters in Browse all.
- **Arrows:** starts on Resume. ▶ goes to the next episode, ◀ from the first column returns. ▼ from Extras or from the last row of episodes goes to the seasons. OK on an episode plays it.

### 6.8 Collections

<img src="screens/08-collections.png" width="720">

- **Tray:** one slot per collection, A–Z, over 172°. The selected one is always straight up, white and raised to r 372. The others take the main color of their cover (`tint::poster_hue`). More than 60: show the 60 around the selected one.
- **Slide** at (430, 44), 1060 × 596: the collection's artwork, title, `7 movies · 1979 – 2024 · 3 watched`, **Play next** and **Open**, and up to seven of its movies with years. The next one to watch is outlined.
- The collections before and after it are on the sides at 34 %, with their names.
- **▲ ▼, and the wheel, turn the tray.** ◀ ▶ moves between Play next and Open; past the ends it turns the tray too. The tray goes round from Z to A.
- Typing a letter goes to the first collection that starts with it.
- Turning: the tray moves one slot in 200 ms and the slide changes with a 200 ms fade. Load the artwork and movies after a 250 ms rest.
- No artwork: use the next movie's backdrop, else the collection's poster over its color.
- ▼ turns the tray here, so **Back** is the way to the lens.

### 6.9 One collection

| Large | Small |
|---|---|
| <img src="screens/09-collection-years.png" width="440"> | <img src="screens/10-collection-decades.png" width="440"> |

- **The beam is the selector.** The current step is 84 px at y 404, with up to three before and after it, 88 px apart. Steps without movies are left out.
- **Six posters** of 200 × 300 for that step, three on each side: x 96, 328, 560, 1160, 1392, 1624. Title and year under each, ✓ when watched.
- Bottom left: the selected movie's title, year, length and rating.
- Top right: **Order** (release, A–Z, the collection's own) and **Hide watched**.

| Collection | One step is |
|---|---|
| Six movies or fewer | No selector. All of them at once, with their count in the beam |
| No year has more than two movies | A decade ("70s") |
| Otherwise | A year |
| Order isn't release | Six movies. The beam shows "1–6", "7–12" |

- **▼ or the wheel:** the next six of the same step, then the next step. The beam says "1–6 of 8 ▾" when there are more. **▲** goes back.
- **◀ ▶** only moves the highlight between the six, and stops at the ends.
- ▲ on the first step goes to Order and Hide watched. Clicking a step goes to it. OK opens the Movie page.
- Opens on the next movie to watch, or on the movie it was opened from.
- `nav/decades.rs` already groups by decade.

### 6.10 Sports

| Scoreboard | Competitions |
|---|---|
| <img src="screens/11-scoreboard.png" width="440"> | <img src="screens/12-competitions.png" width="440"> |

**The two pages look and work alike**, and switching keeps the league.

- **Fan:** All, then each league or event type that has games. The names come from the data. Text gets smaller from ten on.
- **Left:** the Scoreboard / Competitions switch. Scoreboard adds the day with ‹ ›, and the number of live, later and final games. Competitions adds the dates and the number of games.
- **Scoreboard:** cards of 406 × 172, three across, three rows in view: live, then later by time, then final. Live cards fade between the two teams' colors under 44 % black; the rest are `#1B1E28`. The leading score is bold.
- **Competitions:** two days side by side, rows of 88 px with time, teams, league, place and channel. Five a day, then "9 more", which opens the whole day in both columns. ▼ brings the next two days.
- **Arrows:** starts on the first card. ◀ from the first column goes to the fan, ▲ from the first row to the switch. OK opens the game's link.
- Loading, failed and empty use the shared texts, with OK to try again.

### 6.11 Settings

| Front | Inside a section |
|---|---|
| <img src="screens/13-settings.png" width="440"> | <img src="screens/14-settings-display.png" width="440"> |

`shared/settings.slint` with this style:

| Field | Value |
|---|---|
| Fonts | Outfit |
| `text` / `sub` / `muted` | `#FFFFFF` / `#D5D9E2` / `#AEB4C0` |
| `accent` / `on-accent` | `#7EE0B0` / `#0C2219` |
| `card` / `card-focus` | `#171A22` / `#262A35` |
| `ring` | `#FFFFFF` |
| `card-radius` / `row-radius` / `button-radius` | 34 / 22 / 32 |
| `icon-radius` / `icon-ink` | 0.5 / `#12161D` |
| `icon-tints` | `#FFE2A0` `#8AB4FF` `#FF9D8A` `#FFD27A` `#B79BFF` `#8FE3C0` `#C8CED8` `#FF8A80` |

The shared page decides which settings there are and their texts. The picture is only a sample.

---

## 7. Opening: slide tray (3.2 s)

Play once when the application starts with Beam active. Switching to Beam in the picker goes straight to Home.

<img src="screens/15-opening-frames.png" width="720">

Frames at 0.25, 0.8, 1.25, 1.4, 1.5, 1.6, 1.75, 1.95 and 3.2 s. Home is laid out underneath from the start, so nothing jumps at the end.

| Start (ms) | Length | What |
|---|---|---|
| 0 | 300 | The Home lens fades in, from 80 % size |
| 0 | 1180 | Tray of 45 slots, r 300 to 392, 8° apart, in the six section colors, turns from −200° to 0° and slows down |
| 150 | 420 | Clock, date and Leaf line fade in |
| 1150 | 700 | The top slot turns white, rises 26 px, and fades out from 1640 |
| 1200 | 420 | The glow fades in |
| 1280 | 300 | A thin beam with the artwork shoots up from C |
| 1560 | 350 | The tray shrinks to 86 % and fades out |
| 1580 | 500 | The beam widens to the full middle ray |
| 1650 | 550 | The side rays unfold from the middle, 60 ms apart |
| 2000 | 420 | Their labels fade in, 60 ms apart |
| 1980 | 460 | Title and buttons rise 26 px and fade in |
| 2120 | 400 | The four circles pop up, 80 ms apart |
| 2200 | 800 | The Leaf ring fills |

- **In `intro.rs`:** the logo stage is everything up to 1150 ms, the reveal the rest (2050 ms). Put the numbers in `src/beam/intro_frame.rs`, with tests, as Orbit and Float do.
- **Home's data isn't there yet:** the tray keeps turning slowly, 20° a second, until it is or `max_hold_secs` is over. Then it settles on the nearest slot in 300 ms and goes on.
- Any key jumps to the end.
- **Picker preview** (`dash_preview.slint`): background `#07080C`, a yellow half circle at the bottom center, a teal middle ray and three colored rays on each side.

---

## 8. Data that isn't there yet

| Needed | Now | Do |
|---|---|---|
| Collection years, watched and movies on the Collections page | Only after `preview-collection` | Call it after the 250 ms rest. Until then show the title and count |
| Collection artwork, wide | Poster only | Use the server's art if it has any, else the fallbacks in 6.8 |
| Length and rating on One collection | Not in `CollectionItemData` | Add them if Plex sends them with the list. Else show the year alone |
| Team colors | Not in the data | Take them from the team's logo with `tint::poster_hue`. No logo: `#2A2E39` |
| Last used per app | `format::last_used` has the wording | Use it |
| Letters that run on into each other | One letter at a time | Append the next letter's titles, and tell Slint which letter each row belongs to |

---

## 9. Commits

1. `Beam: register the dashboard, shell, stub, theme and font`
2. `Beam: lens, rays and a first Home, to test the drawing`: **stop here for Jason's check on the TV**
3. `Beam: Home, focus and the lens as menu`
4. `Beam: Apps and Information`
5. `Beam: Library and Browse all`
6. `Beam: Movie and Show`
7. `Beam: Collections and one collection`
8. `Beam: Scoreboard and Competitions`
9. `Beam: Settings style and picker preview`
10. `Beam: slide tray opening`
11. `Beam: walk test, page pictures, docs and changelog`

After the first TV check, pause for Jason’s visual approval after each completed page, even when two pages share a planned commit.

A new dashboard is a **minor** version: 1.28.0 (Windows took 1.27.0). Bump it only after Jason's live test.

### Memory-capped commands

```bash
systemd-run --user --scope -p MemoryMax=6G -p MemorySwapMax=14G choom -n 1000 -- nice -n 10 \
  cargo run -j 1 -p tvdash --no-default-features --features ui-beam -- --windowed --layout tv
```

```bash
systemd-run --user --scope -p MemoryMax=6G -p MemorySwapMax=14G choom -n 1000 -- nice -n 10 \
  cargo test -j 1 -p tvdash --no-default-features --features ui-beam -- --test-threads=1
```

### Tests

- Every fan, tray and step size: 1, 2, 7, 28 and 60 items. No overlap, nothing past ±86°
- One collection: which step is used, six at a time, "7–8 of 8", and ▲ ▼ over the edges of a step
- Browse all: the letter follows the row, both ways, and skips empty letters
- ◀ ▶ never changes the list on One collection
- The walk in `walk.rs`, with the shared Sports setting on and off. Beam must keep Sports visible in both cases. Check the Leaf while charging, done and idle.

### To check on the TV

- [ ] The edges of the rays and the round shapes are clean, at 1080p and 4K
- [ ] The opening, sweeping light and tray run smoothly
- [ ] Always exactly one white outline
- [ ] Every page can be left with the remote alone
- [ ] The air mouse highlights everything the remote can reach
- [ ] Text on the glow is easy to read from the couch
- [ ] Browse all scrolls from one letter into the next without stopping
- [ ] Switching from Beam to another dashboard and back leaves nothing behind

---

## 10. Chosen, and assumed

**Chosen by Jason (2026-12-25):** every page in the pictures, the smaller lens with the clock on every page except Home, the shared Settings page, no sideways scrolling, how Browse all scrolls and reaches its letters, One collection's year selector with six titles and decades for small collections, the same look for Scoreboard and Competitions, and the slide tray opening.

**Confirmed on 2026-12-26.** Keep Sports visible, use the empty Home fallback, wrap the tray from Z to A, show the Leaf ring on the lens only while charging or done, and play the opening only at application startup.

**Working interpretation.** Back on Home returns focus to Resume or Play.

**Assumed, and easy to change:** the arrow moves not named above, Back going to the lens, what happens when Home's data is late, how many slots and seasons fit before they get smaller, "9 more" on busy days, the rest and movement times, the shared player controls instead of Beam's own dock, and all of section 8.

**Left out of v1:** the phone's lens screen, texts and calls, the "Under the TV" settings, the Leaf alarm, and followed teams.
